(ns linked-list-test (:import [java.util LinkedList List]))
(let [^List pending (LinkedList.)
      alias pending]
  (prn (seq pending))
  (prn (.addAll pending 0 []) (.addAll pending 0 [:a nil :c]))
  (prn (.addAll pending 1 '(:before :after)) (vec (seq alias)))
  (prn (.remove pending (int 2)) (vec (seq alias)))
  (prn (.remove pending (int 2)) (vec (seq alias)))
  (prn (try (.addAll pending 4 []) (catch IndexOutOfBoundsException _ :insert)))
  (prn (try (.remove pending (int -1)) (catch IndexOutOfBoundsException _ :remove)))
  (prn (vec (seq alias))))
(let [^List pending (java.util.LinkedList.)]
  (.addAll pending 0 [:initial])
  (let [snapshot (vec (seq pending))]
    (.addAll pending 1 [:tail])
    (prn (vec snapshot) (vec (seq pending)))))
(let [^List pending (LinkedList.)]
  (.addAll pending 0 [:a :b])
  (prn (.addAll pending 1 pending) (vec (seq pending)))
  (prn (instance? List pending) (instance? LinkedList pending)
       (instance? List []) (instance? List '()) (instance? List {})))
