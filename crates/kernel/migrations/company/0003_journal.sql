-- The journal is read from the latest, whole or for one thing at a time.
CREATE INDEX events_time_idx ON kernel.events (occurred_at, id);
CREATE INDEX events_kind_idx ON kernel.events (kind, occurred_at, id);
CREATE INDEX events_type_idx ON kernel.events (object_type, occurred_at, id);
CREATE INDEX events_actor_idx ON kernel.events (actor, occurred_at, id);
-- What an event led to.
CREATE INDEX events_cause_idx ON kernel.events (cause_id) WHERE cause_id IS NOT NULL;
CREATE INDEX deliveries_event_idx ON kernel.deliveries (event_id);
