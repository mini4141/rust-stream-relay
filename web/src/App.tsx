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
  const base = useRef<Snapshot | null>(null);

  useEffect(() => {
    const es = new EventSource("/api/events");
    es.onmessage = (e) => {
      const s: Snapshot = JSON.parse(e.data);
      const p = prev.current;
      if (p && s.ts > p.ts) {
        const d = (s.nodes[0]?.received ?? 0) - (p.nodes[0]?.received ?? 0);
        setRate(Math.round((d * 1000) / (s.ts - p.ts)));
      }
      if (!base.current) base.current = s;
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
  // Compare what arrived since this page was opened, so restarts of one component do not skew the check.
  const b0 = base.current;
  const d = (cur?: number, old?: number) => (cur ?? 0) - (old ?? 0);
  const dA = d(a?.received, b0?.nodes[0]?.received);
  const dFwd = d(a?.forwarded, b0?.nodes[0]?.forwarded);
  const dB = d(b?.received, b0?.nodes[1]?.received);
  const dK = d(kafka.unique, b0?.consumer?.kafka.unique);
  const dR = d(rabbit.unique, b0?.consumer?.rabbitmq.unique);
  const match = dA > 0 && dA === dFwd && dA === dB && dA === dK && dA === dR;

  return (
    <main data-loaded={snap ? "1" : "0"}>
      <header>
        <h1>Rust Stream Relay</h1>
        <span className={match ? "badge ok" : "badge"} data-testid="match">{match ? "counts match" : dA > 0 ? "settling" : "idle"}</span>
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
