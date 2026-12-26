(prn (let [inc dec str (fn [_] :local)]
       [(inc 1) ((identity inc) 1) (str 1) ((identity str) 1)]))
(prn ((fn [inc str] [(inc 1) ((identity str) nil)]) dec (fn [_] :local)))
(prn (letfn [(inc [n] (- n 1)) (str [_] :local)] [((identity inc) 1) (str 1)]))
