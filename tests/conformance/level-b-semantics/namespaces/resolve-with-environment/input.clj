(ns app.main)

(def answer 42)

(println (resolve {} 'map) (resolve '{map true} 'map))
(println (resolve {} 'answer) (resolve {'answer nil} 'answer))
(println (ns-resolve 'app.main {} 'answer) (ns-resolve 'app.main '{answer 1} 'answer))
(println (resolve {} 'no-such-name))
(let [env {'x 1}]
  (println (resolve env 'x) (resolve (dissoc env 'x) 'answer)))
