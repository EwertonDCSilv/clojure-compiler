(ns collections.empty-list-evaluation)

(prn ())
(prn [(list? ()) (seq? ()) (empty? ()) (count ())])
(prn [(= () '()) (= () `()) (= () (list)) (identical? (seq ()) nil)])
(prn (conj () 1) (into () [1 2]))
(prn (let [x ()] [x (vector x ())]))
(prn ((fn [] ())))
