;; deftype fields live in the instance (#1387): more fields than a host
;; object's fixed slots, mutable fields written in place, compiler thunks that
;; see later writes, closures that keep the value they saw, and identity.
(defprotocol Cursor
  (advance [c])
  (snapshot [c])
  (reader [c])
  (count-to [c n])
  (guarded [c])
  (rename [c s]))

(deftype Wide [a b c d ^:unsynchronized-mutable ^long pos
               ^:unsynchronized-mutable label f g]
  Cursor
  (advance [_] (set! pos (inc pos)) pos)
  (snapshot [_] [a b c d pos label f g])
  ;; The closure keeps the value of pos it saw when it was made.
  (reader [_] (let [seen (fn [] pos)] (set! pos (+ pos 10)) [(seen) pos]))
  ;; loop and try bodies read and write the field itself.
  (count-to [_ n] (loop [] (when (< pos n) (set! pos (inc pos)) (recur))) pos)
  (guarded [_] (try (set! label :in-try) (throw (ex-info "x" {}))
                    (catch Exception _ [label pos])
                    (finally (set! pos (* 2 pos)))))
  (rename [this s] (set! label s) this))

(def w (Wide. 1 2 3 4 0 :start [:f] "g"))
(prn (advance w) (advance w) (snapshot w))
(prn (reader w) (snapshot w))
(prn (count-to w 20) (guarded w) (snapshot w))
(prn (identical? w (rename w "renamed")) (snapshot w))
(prn (= w w) (= w (Wide. 1 2 3 4 0 :start [:f] "g")) (= (hash w) (hash w)))
(prn (instance? Wide w) (= Wide (type w)) (map? w))

;; Each instance owns its fields; a field holds the only reference to a value.
(def ws (vec (for [i (range 200)] (Wide. i (str "b" i) (vec (range i)) {:i i} 0 nil (atom i) (list i)))))
(dotimes [_ 3] (doseq [x ws] (advance x)))
(prn (reduce + (map #(nth (snapshot %) 4) ws))
     (reduce + (map #(count (nth (snapshot %) 2)) ws))
     (reduce + (map #(deref (nth (snapshot %) 6)) ws))
     (-> (snapshot (peek ws)) (update 2 count) (update 6 deref)))
