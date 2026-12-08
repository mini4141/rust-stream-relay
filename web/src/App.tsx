import { useEffect, useRef, useState } from "react";

type Node = { node: string; received: number; forwarded: number; deduped: number; published: number };
type Source = { messages: number; unique: number };
type Snapshot = { ts: number; nodes: Node[]; consumer: { kafka: Source; rabbitmq: Source } | null };

const empty: Source = { messages: 0, unique: 0 };

function Counter({ label, value }: { label: string; value: number }) {
  return (
    <div className="counter">
      <div className="value" data-testid={label}>{value.toLocaleString()}</div>
      <div className="label">{label}</div>
    </div>
  );
}

export function App() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [rate, setRate] = useState(0);
  const [busy, setBusy] = useState(false);
  const [last, setLast] = useState<string>("");
  const prev = useRef<Snapshot | null>(null);

  useEffect(() => {
    const es = new EventSource("/api/events");
    es.onmessage = (e) => {
      const s: Snapshot = JSON.parse(e.data);
      const p = prev.current;
      if (p && s.ts > p.ts) {
        const d = (s.nodes[0]?.received ?? 0) - (p.nodes[0]?.received ?? 0);
        setRate(Math.round((d * 1000) / (s.ts - p.ts)));
      }
      prev.current = s;
      setSnap(s);
    };
    return () => es.close();
  }, []);

  async function send() {
    setBusy(true);
    try {
      const r = await fetch("/api/send?n=1000", { method: "POST" });
      const j = await r.json();
      setLast(`${j.acked} acked in ${j.elapsed_ms} ms (${j.msgs_per_sec} msg/s)`);
    } finally {
      setBusy(false);
    }
  }

  const a = snap?.nodes.find((n) => n.node.endsWith("a"));
  const b = snap?.nodes.find((n) => n.node.endsWith("b"));
  const kafka = snap?.consumer?.kafka ?? empty;
  const rabbit = snap?.consumer?.rabbitmq ?? empty;
  const match = !!a && !!b && a.forwarded > 0 && a.forwarded === b.received && kafka.unique === a.received && rabbit.unique === b.received;

  return (
    <main>
      <header>
        <h1>Rust Stream Relay</h1>
        <span className={match ? "badge ok" : "badge"} data-testid="match">{match ? "counts match" : "counts differ or idle"}</span>
        <span className="rate" data-testid="throughput">{rate} msg/s</span>
        <button onClick={send} disabled={busy}>{busy ? "Sending…" : "Send 1,000 into relay A"}</button>
      </header>
      {last && <p className="last">{last}</p>}
      <section className="cards">
        {[a, b].map((n, i) => (
          <article key={i}>
            <h2>{n?.node ?? (i === 0 ? "relay-a" : "relay-b")} <small>{i === 0 ? "gRPC in, QUIC out, Kafka" : "QUIC in, RabbitMQ"}</small></h2>
            <div className="row">
              <Counter label={`${i === 0 ? "a" : "b"} received`} value={n?.received ?? 0} />
              <Counter label={`${i === 0 ? "a" : "b"} forwarded`} value={n?.forwarded ?? 0} />
              <Counter label={`${i === 0 ? "a" : "b"} deduped`} value={n?.deduped ?? 0} />
              <Counter label={`${i === 0 ? "a" : "b"} published`} value={n?.published ?? 0} />
            </div>
          </article>
        ))}
        <article>
          <h2>consumer <small>what the queues hold</small></h2>
          <div className="row">
            <Counter label="kafka" value={kafka.unique} />
            <Counter label="rabbitmq" value={rabbit.unique} />
          </div>
        </article>
      </section>
    </main>
  );
}
