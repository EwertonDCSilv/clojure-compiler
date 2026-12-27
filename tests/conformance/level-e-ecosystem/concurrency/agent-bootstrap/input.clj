(let [a (agent [])]
  (send a (fn [xs]
            (send a conj :nested)
            (conj xs :outer)))
  (await a)
  (send-off a conj :last)
  (await a)
  (prn (instance? clojure.lang.Agent a) @a (agent-error a)))
(let [a (agent 0 :error-mode :continue)]
  (send a (fn [_] (throw (ex-info "action" {}))))
  (send a inc)
  (await a)
  (prn @a (agent-error a)))
(shutdown-agents)
