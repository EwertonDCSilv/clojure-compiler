(let [log (atom [])]
  (try (swap! log conj :body) (finally (swap! log conj :finally)))
  (prn @log))
