use super::*;
use time::{PrimitiveDateTime, macros::format_description};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub(in crate::field) struct Reservation {
    id: Uuid,
    pub(in crate::field) vehicle: Option<Uuid>,
    pub(in crate::field) driver: Option<Uuid>,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::field) struct Ride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    join: Option<Uuid>,
    vehicle: Option<Uuid>,
    driver: Option<Uuid>,
    seats: u8,
    pub(super) at: String,
    pub(super) minutes: u16,
    verified: bool,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::field) enum Decision {
    Adopt {
        id: Uuid,
        code: String,
    },
    Decline {
        id: Uuid,
    },
    Approve {
        id: Uuid,
        call: Uuid,
        verified: bool,
    },
    Plan {
        id: Uuid,
        ride: Ride,
    },
    Step {
        id: Uuid,
        stage: Stage,
    },
}
impl Decision {
    fn id(&self) -> Uuid {
        match self {
            Self::Adopt { id, .. }
            | Self::Decline { id }
            | Self::Approve { id, .. }
            | Self::Plan { id, .. }
            | Self::Step { id, .. } => *id,
        }
    }
}

impl Board {
    fn assignment_place(&self, e: &Entry) -> laravel::Result<u32> {
        let c = self
            .calls
            .iter()
            .find(|c| Some(c.id) == e.call)
            .or_abort(422)?;
        Ok(self.node(c.site)?.place)
    }

    // The parent operation row is locked throughout a decision. Concurrent
    // approvals cannot take the last passenger seat twice.
    async fn shared_seat(
        &self,
        tx: &mut Transaction<'_>,
        op: &str,
        guest: &Entry,
        ride: &Ride,
        host: Uuid,
    ) -> laravel::Result<()> {
        check(
            ride.vehicle.is_none() && ride.driver.is_none() && ride.seats == 0 && host != guest.id,
        )?;
        let id = host.to_string();
        let row=db::query!(tx,"SELECT data::text AS payload FROM aidflow_community WHERE op::text={op} AND id::text={id} FOR UPDATE").select_one().await?.or_abort(422)?;
        let raw: String = row.try_get("payload")?;
        let leader: Entry = serde_json::from_str(&raw)?;
        let plan = leader.ride.as_ref().or_abort(422)?;
        let (
            Help::Volunteer {
                mode: Mode::Ride,
                place,
                date,
                ..
            },
            Help::Volunteer {
                mode,
                place: start,
                date: day,
                seats,
                ..
            },
        ) = (&guest.help, &leader.help)
        else {
            return Err(laravel::abort(422));
        };
        check(
            leader.stage == Stage::Planned
                && plan.join.is_none()
                && plan.minutes == ride.minutes
                && plan.at == ride.at
                && place == start
                && date == day
                && self.assignment_place(&leader)? == self.assignment_place(guest)?,
        )?;
        let free = match mode {
            Mode::Own => *seats,
            Mode::Ride => plan.seats.saturating_sub(1),
            Mode::SelfManaged => 0,
        };
        let count:i64=db::query!(tx,"SELECT count(*) AS passengers FROM aidflow_community WHERE op::text={op} AND data->>'stage'='planned' AND data->'ride'->>'join'={id}").select_one().await?.or_abort(500)?.try_get("passengers")?;
        check(count < i64::from(free))
    }

    async fn group_step(
        &mut self,
        tx: &mut Transaction<'_>,
        op: &str,
        e: &Entry,
        next: Stage,
    ) -> laravel::Result<()> {
        if e.ride.as_ref().is_some_and(|r| r.join.is_some()) {
            return check(next == Stage::Cancelled);
        }
        let id = e.id.to_string();
        let rows=db::query!(tx,"SELECT data::text AS payload FROM aidflow_community WHERE op::text={op} AND data->'ride'->>'join'={id} AND data->>'stage' IN ('planned','outbound','serving','returning') FOR UPDATE").select().await?;
        check(next != Stage::Cancelled || rows.is_empty())?;
        for row in rows {
            let raw: String = row.try_get("payload")?;
            let mut passenger: Entry = serde_json::from_str(&raw)?;
            check(passenger.stage == e.stage)?;
            passenger.set(next);
            let key = passenger.id.to_string();
            let data = serde_json::to_string(&passenger)?;
            db::query!(tx,"UPDATE aidflow_community SET data=CAST({data} AS text)::jsonb,updated=now() WHERE op::text={op} AND id::text={key}").update().await?;
            if next == Stage::Completed {
                self.rides.retain(|r| r.id != passenger.id)
            }
        }
        Ok(())
    }
    async fn reserve_ride(
        &mut self,
        tx: &mut Transaction<'_>,
        op: &str,
        e: &Entry,
        ride: &Ride,
    ) -> laravel::Result<()> {
        let Help::Volunteer {
            date, mode, hours, ..
        } = e.help
        else {
            return Err(laravel::abort(422));
        };
        let when = PrimitiveDateTime::parse(
            &ride.at,
            format_description!("[year]-[month]-[day]T[hour]:[minute]"),
        )
        .map_err(|_| laravel::abort(422))?;
        check(
            e.stage == Stage::Approved
                && ride.verified
                && date >= Day::today()
                && json!(date) == when.date().to_string()
                && ride.at.len() == 16
                && (1..=480).contains(&ride.minutes)
                && ride.minutes * 2 < u16::from(hours) * 60,
        )?;
        if let Some(host) = ride.join {
            self.shared_seat(tx, op, e, ride, host).await?;
        } else if mode == Mode::Ride {
            let vehicle = ride.vehicle.or_abort(422)?;
            let driver = ride.driver.or_abort(422)?;
            let who = driver.to_string();
            let v = self
                .vehicles
                .iter()
                .find(|v| v.id == vehicle)
                .or_abort(422)?;
            check(
                !matches!(v.kind.as_str(), "truck" | "bike")
                    && (1..=60).contains(&ride.seats)
                    && (v.kind != "car" || ride.seats <= 8)
                    && self.members.contains(&who)
                    && !self
                        .deliveries
                        .iter()
                        .any(|d| d.active() && (d.operator == driver || d.vehicle == vehicle))
                    && !self
                        .rides
                        .iter()
                        .any(|r| r.vehicle == Some(vehicle) || r.driver == Some(driver)),
            )?;
            reserve_operator(tx, op, driver).await?;
        } else {
            check(ride.vehicle.is_none() && ride.driver.is_none() && ride.seats == 0)?;
        }
        self.rides.push(Reservation {
            id: e.id,
            vehicle: ride.vehicle,
            driver: ride.driver,
        });
        Ok(())
    }

    pub(in crate::field) async fn decide(
        &mut self,
        tx: &mut Transaction<'_>,
        op: &str,
        d: &Decision,
        nonce: Uuid,
        u: &User,
    ) -> laravel::Result<()> {
        fail(manager(&u.role), 403)?;
        let key = d.id().to_string();
        let admin = u.role == "admin";
        let row=db::query!(tx,"SELECT data::text AS payload FROM aidflow_community WHERE id::text={key} AND (op::text={op} OR ({admin} AND op IS NULL)) FOR UPDATE").select_one().await?.or_abort(404)?;
        let raw: String = row.try_get("payload")?;
        let mut e: Entry = serde_json::from_str(&raw)?;
        match d {
            Decision::Adopt { code, .. } => {
                fail(e.stage == Stage::Pending, 409)?;
                let c = self.opportunity(e.call.or_abort(422)?)?;
                let o = self.gift(c, &e.help, e.id, code.clone())?;
                self.offer(&o, nonce, u)?;
                e.donation = Some(nonce);
                e.set(Stage::Adopted);
            }
            Decision::Decline { .. } => {
                fail(e.stage == Stage::Pending, 409)?;
                e.set(Stage::Declined);
            }
            Decision::Approve { call, verified, .. } => {
                fail(e.stage == Stage::Pending, 409)?;
                let Help::Volunteer { date, skill, .. } = e.help else {
                    return Err(laravel::abort(422));
                };
                let c = self.opportunity(*call)?;
                check(
                    *verified
                        && e.call.is_none_or(|prev| prev == *call)
                        && c.skill == Some(skill)
                        && date >= Day::today()
                        && date <= c.until
                        && c.assigned < c.seats,
                )?;
                self.calls
                    .iter_mut()
                    .find(|c| c.id == *call)
                    .or_abort(422)?
                    .assigned += 1;
                e.call = Some(*call);
                e.set(Stage::Approved);
            }
            Decision::Plan { ride, .. } => {
                self.reserve_ride(tx, op, &e, ride).await?;
                e.ride = Some(ride.clone());
                e.set(Stage::Planned);
            }
            Decision::Step { stage, .. } => {
                use Stage::*;
                check(matches!(
                    (e.stage, *stage),
                    (Planned, Outbound)
                        | (Outbound, Serving)
                        | (Serving, Returning)
                        | (Returning, Completed)
                        | (Approved | Planned, Cancelled)
                ))?;
                if *stage == Outbound
                    && let Some(driver) = e.ride.as_ref().and_then(|v| v.driver)
                {
                    let who = driver.to_string();
                    db::query!(tx,"SELECT id FROM aidflow_users WHERE id::text={who} AND active AND approved AND NOT force_change AND role IN ('driver','volunteer','responder') FOR SHARE").select_one().await?.or_abort(422)?;
                }
                self.group_step(tx, op, &e, *stage).await?;
                if *stage == Cancelled {
                    let c = self
                        .calls
                        .iter_mut()
                        .find(|c| Some(c.id) == e.call)
                        .or_abort(422)?;
                    c.assigned = c.assigned.checked_sub(1).or_abort(422)?;
                }
                if matches!(stage, Cancelled | Completed) {
                    self.rides.retain(|r| r.id != e.id)
                }
                e.set(*stage);
            }
        }
        let data = serde_json::to_string(&e)?;
        // A general application is bound to one operation only on explicit assignment.
        let bind = e.call.is_some();
        let wrote=db::query!(tx,"UPDATE aidflow_community SET data=CAST({data} AS text)::jsonb,updated=now(),op=CASE WHEN {bind} THEN CAST({op} AS text)::uuid ELSE op END WHERE id::text={key}").update().await?;
        fail(wrote == 1, 409)
    }
}
