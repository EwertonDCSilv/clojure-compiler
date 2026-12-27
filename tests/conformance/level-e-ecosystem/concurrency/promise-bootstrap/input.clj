(let [p (promise)]
  (prn (realized? p) (deref p 0 :pending))
  (prn (identical? p (deliver p nil)) (realized? p) @p (deliver p :ignored)))
(let [p (promise)]
  @(future (deliver p 42))
  (prn (deref p 0 :pending) (realized? p)))
(shutdown-agents)
