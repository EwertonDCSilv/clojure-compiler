;; An atom carries a metadata map: set by :meta, replaced by reset-meta!/alter-meta!.
(def a (atom 1 :meta {:k 1}))
(prn (meta a) (meta (atom 2)) @a)
(prn (reset-meta! a {:x 2}) (meta a))
(prn (alter-meta! a assoc :y 3) (meta a))
(prn (alter-meta! a dissoc :x :y) (reset-meta! a nil) (meta a))
;; Values that are not references throw ClassCastException.
(prn (try (reset-meta! [1] {}) (catch ClassCastException e (class e))))
(prn (try (alter-meta! (volatile! 1) assoc :a 1) (catch ClassCastException e (class e))))
(prn (meta (volatile! 1)) (meta (delay 1)))
;; The metadata is independent of the value and survives allocation.
(swap! a inc)
(reset-meta! a {:big (vec (range 100))})
(dotimes [_ 200] (vec (range 50)))
(prn (count (:big (meta a))) (peek (:big (meta a))) @a)
