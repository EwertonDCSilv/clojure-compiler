(ns e.agent-send)

;; An agent applies each action of `send` and `send-off` in order on another
;; thread; `await` waits for the actions sent so far.
(defn -main []
  (let [a (agent [])]
    (send a conj 1)
    (send-off a conj 2)
    (await a)
    (println @a (agent-error a))))
(-main)
(shutdown-agents)
