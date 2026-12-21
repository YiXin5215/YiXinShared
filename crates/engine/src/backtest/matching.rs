//! `BacktestEngine` 的finalize_tick_bar、match_pending_tick、mark职责。

use super::*;

impl BacktestEngine {
    /// 把一段 tick 合成 bar：驱动 on_bar、收集订单、记录权益点。
    pub(super) fn finalize_tick_bar(&mut self, acc: BarAcc) -> Result<()> {
        let bar = Bar::new(
            acc.instrument,
            acc.trading_day,
            acc.last_dt,
            acc.open,
            acc.high,
            acc.low,
            acc.close,
            acc.volume,
            acc.open_interest,
        );
        self.ctx
            .begin_bar(&bar, &self.book.positions(), self.book.account());
        self.sync_strategy_orders();
        self.strategy.on_bar(&mut self.ctx, &bar)?;
        self.collect_indicators(bar.dt);
        self.flush_strategy_logs();
        self.apply_strategy_cancels(bar.dt);
        let requests = self.ctx.drain_orders();
        self.enqueue_batch(requests, bar.dt, bar.trading_day);
        let a = self.book.account();
        self.equity.push(EquityPoint {
            dt: bar.dt,
            trading_day: bar.trading_day,
            equity: a.equity.yuan(),
            balance: a.balance.yuan(),
            unrealized: a.unrealized_pnl.yuan(),
            margin: a.margin.yuan(),
            available: a.available.yuan(),
        });
        Ok(())
    }

    /// tick 级撮合：只有「更早 tick 产生的挂单」参与当前 tick 撮合，
    /// 防未来函数口径与 bar 级一致（`try_match_tick` 内部再兜底一次）。
    ///
    /// `tick_volume` 是该 tick 的成交增量，作为成交量封顶样本。
    pub(super) fn match_pending_tick(&mut self, tick: &Tick, tick_volume: i64) {
        let pending = std::mem::take(&mut self.pending);
        let mut keep = Vec::with_capacity(pending.len());
        for order in pending {
            if order.request.instrument != tick.instrument {
                keep.push(order);
                continue;
            }
            // GTD 有效期：到期（含到期时刻）未成交撤销。
            if let Some(vu) = order.request.valid_until {
                if vu <= tick.dt {
                    let already = self
                        .orders
                        .get(&order.id)
                        .map(|o| o.filled_qty)
                        .unwrap_or(0);
                    self.update_order_status(
                        order.id,
                        OrderStatus::Canceled,
                        already,
                        None,
                        Some("GTD 有效期已过".into()),
                        tick.dt,
                    );
                    self.log("INFO", tick.dt, format!("订单 #{} GTD 到期撤销", order.id));
                    continue;
                }
            }
            // 双腿时序偏差：后腿按配置空转若干次撮合，期间不参与成交。
            // 同 tick 产生的那次尝试只是防未来函数，不计入延迟。
            if order.skip_bars > 0 {
                let mut order = order;
                if order.created_at < tick.dt {
                    order.skip_bars -= 1;
                }
                keep.push(order);
                continue;
            }
            let mut order = order;
            Self::apply_trailing_tick(&mut order, tick.last);
            let Some(spec) = self.specs.spec(&tick.instrument) else {
                let msg = format!("缺少合约规格 {}", tick.instrument);
                self.reject_order(order.id, tick.dt, &msg);
                continue;
            };
            let already = self
                .orders
                .get(&order.id)
                .map(|o| o.filled_qty)
                .unwrap_or(0);
            let remaining = order.request.qty - already;
            if remaining <= 0 {
                continue;
            }
            let mut sub = order.clone();
            // 冰山单：本批次最多暴露 `display_qty` 手，成交后以同价补挂下一批。
            sub.request.qty = visible_qty(&order.request, remaining);
            match matcher::try_match_tick(
                &sub,
                tick,
                tick_volume,
                self.config.slippage_ticks + order.extra_slip_ticks.max(0),
                self.config.max_fill_participation,
            ) {
                MatchOutcome::Filled { price, qty } => {
                    self.execute_fill(&order, &spec, tick.dt, tick.trading_day, price, qty);
                    let total = already + qty;
                    if total < order.request.qty {
                        if order.request.order_type == yixin_core::OrderType::FAK {
                            // FAK 未成交部分立即撤销，不留待下一 tick。
                            self.update_order_status(
                                order.id,
                                OrderStatus::Canceled,
                                total,
                                None,
                                Some("FAK 未成交部分已撤".into()),
                                tick.dt,
                            );
                        } else {
                            keep.push(order);
                        }
                    }
                }
                MatchOutcome::Pending | MatchOutcome::Blocked => keep.push(order),
                MatchOutcome::Killed(msg) => {
                    self.update_order_status(
                        order.id,
                        OrderStatus::Canceled,
                        already,
                        None,
                        Some(msg.clone()),
                        tick.dt,
                    );
                    self.log("INFO", tick.dt, format!("订单 #{} 被撤: {msg}", order.id));
                }
                MatchOutcome::Rejected(msg) => {
                    self.reject_order(order.id, tick.dt, &msg);
                }
            }
        }
        self.pending = keep;
    }

    pub(super) fn mark(&mut self) {
        let specs = self.specs.clone();
        self.book.mark(&self.last_prices, specs.as_ref());
    }

    /// 移动止损（bar 通道）：多头跟踪最高价抬高触发价，空头跟踪最低价压低触发价。
    ///
    /// 先更新极值再判定触发是保守口径：单根 bar 内「先触发后新高」按普通止损处理。
    pub(super) fn apply_trailing_bar(order: &mut PendingOrder, high: Price, low: Price) {
        let Some(trail) = order.request.trailing_ticks else {
            return;
        };
        if trail <= 0 {
            return;
        }
        match order.request.direction {
            Direction::Sell => {
                let extreme = match order.trail_extreme {
                    Some(e) if e.ticks() >= high.ticks() => e,
                    _ => high,
                };
                order.trail_extreme = Some(extreme);
                let want = extreme.ticks() - trail;
                if let Some(sp) = order.request.stop_price {
                    if want > sp.ticks() {
                        order.request.stop_price = Some(Price(want));
                    }
                }
            }
            Direction::Buy => {
                let extreme = match order.trail_extreme {
                    Some(e) if e.ticks() <= low.ticks() => e,
                    _ => low,
                };
                order.trail_extreme = Some(extreme);
                let want = extreme.ticks() + trail;
                if let Some(sp) = order.request.stop_price {
                    if want < sp.ticks() {
                        order.request.stop_price = Some(Price(want));
                    }
                }
            }
        }
    }

    /// 移动止损（tick 通道）：按最新价更新极值与触发价。
    pub(super) fn apply_trailing_tick(order: &mut PendingOrder, last: Price) {
        let Some(trail) = order.request.trailing_ticks else {
            return;
        };
        if trail <= 0 {
            return;
        }
        match order.request.direction {
            Direction::Sell => {
                let extreme = match order.trail_extreme {
                    Some(e) if e.ticks() >= last.ticks() => e,
                    _ => last,
                };
                order.trail_extreme = Some(extreme);
                let want = extreme.ticks() - trail;
                if let Some(sp) = order.request.stop_price {
                    if want > sp.ticks() {
                        order.request.stop_price = Some(Price(want));
                    }
                }
            }
            Direction::Buy => {
                let extreme = match order.trail_extreme {
                    Some(e) if e.ticks() <= last.ticks() => e,
                    _ => last,
                };
                order.trail_extreme = Some(extreme);
                let want = extreme.ticks() + trail;
                if let Some(sp) = order.request.stop_price {
                    if want < sp.ticks() {
                        order.request.stop_price = Some(Price(want));
                    }
                }
            }
        }
    }

    pub(super) fn match_pending(&mut self, bar: &Bar) {
        let pending = std::mem::take(&mut self.pending);
        let mut keep = Vec::with_capacity(pending.len());
        for order in pending {
            if order.request.instrument != bar.instrument {
                keep.push(order);
                continue;
            }
            // GTD 有效期：到期（含到期时刻）未成交撤销。
            if let Some(vu) = order.request.valid_until {
                if vu <= bar.dt {
                    let already = self
                        .orders
                        .get(&order.id)
                        .map(|o| o.filled_qty)
                        .unwrap_or(0);
                    self.update_order_status(
                        order.id,
                        OrderStatus::Canceled,
                        already,
                        None,
                        Some("GTD 有效期已过".into()),
                        bar.dt,
                    );
                    self.log("INFO", bar.dt, format!("订单 #{} GTD 到期撤销", order.id));
                    continue;
                }
            }
            // 双腿时序偏差：后腿按配置空转若干次撮合，期间不参与成交。
            // 同根 bar 产生的那次尝试只是防未来函数，不计入延迟。
            if order.skip_bars > 0 {
                let mut order = order;
                if order.created_at < bar.dt {
                    order.skip_bars -= 1;
                }
                keep.push(order);
                continue;
            }
            // 移动止损：bar 通道用 bar.high/low 的保守口径（先更新极值再判定触发）。
            let mut order = order;
            Self::apply_trailing_bar(&mut order, bar.high, bar.low);
            let Some(spec) = self.specs.spec(&bar.instrument) else {
                let msg = format!("缺少合约规格 {}", bar.instrument);
                self.reject_order(order.id, bar.dt, &msg);
                continue;
            };
            // 只有剩余手数参与撮合：部分成交后订单继续留在队列里。
            let already = self
                .orders
                .get(&order.id)
                .map(|o| o.filled_qty)
                .unwrap_or(0);
            let remaining = order.request.qty - already;
            if remaining <= 0 {
                continue;
            }
            let mut sub = order.clone();
            // 冰山单：本批次最多暴露 `display_qty` 手，成交后以同价补挂下一批。
            sub.request.qty = visible_qty(&order.request, remaining);
            match matcher::try_match_with(
                &sub,
                bar,
                &spec,
                self.config.slippage_ticks + order.extra_slip_ticks.max(0),
                self.config.max_fill_participation,
            ) {
                MatchOutcome::Filled { price, qty } => {
                    self.execute_fill(&order, &spec, bar.dt, bar.trading_day, price, qty);
                    let total = already + qty;
                    if total < order.request.qty {
                        if order.request.order_type == yixin_core::OrderType::FAK {
                            // FAK 未成交部分立即撤销，不留待下一根 bar。
                            self.update_order_status(
                                order.id,
                                OrderStatus::Canceled,
                                total,
                                None,
                                Some("FAK 未成交部分已撤".into()),
                                bar.dt,
                            );
                        } else {
                            keep.push(order);
                        }
                    }
                }
                MatchOutcome::Pending | MatchOutcome::Blocked => keep.push(order),
                MatchOutcome::Killed(msg) => {
                    self.update_order_status(
                        order.id,
                        OrderStatus::Canceled,
                        already,
                        None,
                        Some(msg.clone()),
                        bar.dt,
                    );
                    self.log("INFO", bar.dt, format!("订单 #{} 被撤: {msg}", order.id));
                }
                MatchOutcome::Rejected(msg) => {
                    self.reject_order(order.id, bar.dt, &msg);
                }
            }
        }
        self.pending = keep;
    }

    pub(super) fn execute_fill(
        &mut self,
        order: &PendingOrder,
        spec: &InstrumentSpec,
        ts: NaiveDateTime,
        trading_day: NaiveDate,
        price: Price,
        qty: i64,
    ) {
        self.trade_seq += 1;
        let seq = self.trade_seq;
        match self.book.apply_fill(
            spec,
            &order.request.instrument,
            order.id,
            order.request.direction,
            order.request.offset,
            price,
            qty,
            ts,
            trading_day,
            seq,
            self.config.close_today_first,
        ) {
            Ok(trade) => {
                if order.request.order_type == yixin_core::OrderType::Market
                    || order.request.order_type == yixin_core::OrderType::Stop
                {
                    // 计成本时要把该腿的额外滑点算进去，否则腿差成本只在
                    // 成交价上体现、汇总额里看不到。
                    let slip_ticks = self.config.slippage_ticks + order.extra_slip_ticks.max(0);
                    let slip = Money(slip_ticks * spec.cents_per_tick_per_lot() * qty);
                    if slip.cents() != 0 {
                        self.book.add_slippage(slip);
                    }
                }
                self.log(
                    "INFO",
                    ts,
                    format!(
                        "成交 {:?} {:?} {}手 @ {}（订单 #{}）",
                        trade.direction, trade.offset, trade.qty, trade.price, order.id
                    ),
                );
                // 累计成交量决定状态：部分成交要报 PartiallyFilled，
                // 否则策略侧的委托视图会误判为“已结束”。
                let before = self
                    .orders
                    .get(&order.id)
                    .map(|o| o.filled_qty)
                    .unwrap_or(0);
                let total = before + qty;
                let status = if total >= order.request.qty {
                    OrderStatus::Filled
                } else {
                    OrderStatus::PartiallyFilled
                };
                self.update_order_status(order.id, status, total, Some(price), None, ts);
                let update = OrderUpdate {
                    order_id: order.id,
                    status,
                    filled_qty: total,
                    last_price: Some(price),
                    message: None,
                    ts,
                    cancel_rejected: false,
                };
                let _ = self.strategy.on_order(&mut self.ctx, &update);
                let _ = self.strategy.on_trade(&mut self.ctx, &trade);
                self.trades.push(trade);
            }
            Err(e) => {
                let msg = e.to_string();
                self.reject_order(order.id, ts, &msg);
            }
        }
    }

    /// 收盘强平：让绩效统计包含所有已实现盈亏。
    pub(super) fn liquidate(&mut self, ts: NaiveDateTime, trading_day: NaiveDate) {
        let positions = self.book.positions();
        for p in positions {
            let Some(spec) = self.specs.spec(&p.instrument) else {
                continue;
            };
            let price = self
                .last_prices
                .get(&p.instrument)
                .copied()
                .unwrap_or_else(|| Price::from_f64(p.avg_price, spec.tick_size));
            let direction = if p.side == Side::Long {
                Direction::Sell
            } else {
                Direction::Buy
            };
            let id = self.next_order_id;
            self.next_order_id += 1;
            let req = OrderRequest::market(p.instrument.clone(), direction, Offset::Close, p.qty());
            let order = Order {
                id,
                request: req.clone(),
                order_ref: format!("{id:06}"),
                order_sys_id: None,
                status: OrderStatus::Pending,
                filled_qty: 0,
                avg_fill_price: None,
                created_at: ts,
                updated_at: ts,
                message: Some("收盘强平".into()),
            };
            self.orders.insert(id, order);
            self.trade_seq += 1;
            let seq = self.trade_seq;
            match self.book.apply_fill(
                &spec,
                &p.instrument,
                id,
                direction,
                Offset::Close,
                price,
                p.qty(),
                ts,
                trading_day,
                seq,
                self.config.close_today_first,
            ) {
                Ok(trade) => {
                    self.log(
                        "INFO",
                        ts,
                        format!("收盘强平 {} {}手 @ {}", p.instrument, p.qty(), price),
                    );
                    self.update_order_status(
                        id,
                        OrderStatus::Filled,
                        p.qty(),
                        Some(price),
                        Some("收盘强平".into()),
                        ts,
                    );
                    self.trades.push(trade);
                }
                Err(e) => {
                    self.reject_order(id, ts, &e.to_string());
                }
            }
        }
    }

    /// 消费所有到期的换月计划：`trading_day` 不晚于当天的计划逐条执行。
    ///
    /// 停牌等原因跳日时可能一次消费多条，逐条平旧开新即可，不会漏换。
    pub(super) fn apply_rolls(&mut self, bar: &Bar) {
        while self.roll_cursor < self.rolls.len()
            && self.rolls[self.roll_cursor].trading_day <= bar.trading_day
        {
            let plan = self.rolls[self.roll_cursor].clone();
            self.roll_cursor += 1;
            self.roll_positions(bar, &plan);
        }
    }

    /// 换月移仓：把持有该合约的持仓按"旧合约平仓 + 新合约同向同手数开仓"重建。
    ///
    /// 两笔都按市价单计滑点，手续费按平仓、开仓各收一次；换月缺口不做额外结算——
    /// 按真实价格平旧开新后，缺口自然计入盈亏，这正是主连"保留真实跳空"的意义。
    fn roll_positions(&mut self, bar: &Bar, plan: &crate::config::RollPlan) {
        let specs = self.specs.clone();
        let slip = self.config.slippage_ticks;
        for p in self.book.positions() {
            if p.qty() <= 0 || p.instrument != bar.instrument {
                continue;
            }
            let Some(spec) = specs.spec(&p.instrument) else {
                continue;
            };
            // 多头移仓 = 卖出旧合约 + 买入新合约（滑点两边都吃亏），空头相反。
            let sign = if p.side == Side::Long { 1 } else { -1 };
            let old = self
                .last_prices
                .get(&p.instrument)
                .copied()
                .unwrap_or_else(|| Price::from_f64(p.avg_price, spec.tick_size));
            let close_px = Price(old.0 - slip * sign);
            let open_px = Price(bar.open.0 + slip * sign);
            let (close_dir, open_dir) = if sign > 0 {
                (Direction::Sell, Direction::Buy)
            } else {
                (Direction::Buy, Direction::Sell)
            };
            let qty = p.qty();
            let message = format!("换月移仓 {}→{}", plan.from, plan.to);
            for (direction, offset, price) in [
                (close_dir, Offset::Close, close_px),
                (open_dir, Offset::Open, open_px),
            ] {
                let id = self.next_order_id;
                self.next_order_id += 1;
                let order = Order {
                    id,
                    request: OrderRequest::market(p.instrument.clone(), direction, offset, qty),
                    order_ref: format!("{id:06}"),
                    order_sys_id: None,
                    status: OrderStatus::Filled,
                    filled_qty: qty,
                    avg_fill_price: Some(price),
                    created_at: bar.dt,
                    updated_at: bar.dt,
                    message: Some(message.clone()),
                };
                self.orders.insert(id, order);
                self.trade_seq += 1;
                let seq = self.trade_seq;
                match self.book.apply_fill(
                    &spec,
                    &p.instrument,
                    id,
                    direction,
                    offset,
                    price,
                    qty,
                    bar.dt,
                    bar.trading_day,
                    seq,
                    self.config.close_today_first,
                ) {
                    Ok(trade) => {
                        let cost = Money(slip * spec.cents_per_tick_per_lot() * qty);
                        if cost.cents() != 0 {
                            self.book.add_slippage(cost);
                        }
                        self.log(
                            "INFO",
                            bar.dt,
                            format!(
                                "{message} {direction:?}{offset:?} {qty}手 @ {price}（缺口 {} tick）",
                                plan.gap_ticks
                            ),
                        );
                        self.trades.push(trade);
                    }
                    Err(e) => {
                        self.log(
                            "ERROR",
                            bar.dt,
                            format!("{message} {direction:?}{offset:?} 失败：{e}"),
                        );
                    }
                }
            }
        }
    }
}
