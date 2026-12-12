(ns probe)
(defprotocol CounterOps
  (advance! [this value])
  (current [this]))

(deftype Counter [^:unsynchronized-mutable field]
  CounterOps
  (advance! [this value]
    (let [snapshot (fn [] field)
          other this]
      (set! field value)
      (let [shadowed (let [field :local] field)
            written (set! field [field :second])]
        [(snapshot) shadowed written field (current other)])))
  (current [_] field))

(deftype* probe/Low probe.Low [^:unsynchronized-mutable field]
  :implements [probe.CounterOps]
  (advance! [_ value]
    (try (set! field value)
         (finally (set! field (conj field :finally)))))
  (current [_] field))

(let [counter (Counter. [:initial])
      untouched (->Counter :untouched)
      low (probe.Low. :before)]
  (println (advance! counter [:first]))
  (println (current counter) (current untouched) (identical? counter untouched))
  (println (advance! low [:star]) (current low)))
