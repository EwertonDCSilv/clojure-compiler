(let [effects (atom 0)
      output (with-out-str
               (let [v (time (swap! effects inc))]
                 (println v)))]
  (prn @effects (boolean (re-find #"^\"Elapsed time: [^\n]+ msecs\"\n1\n$" output))))
