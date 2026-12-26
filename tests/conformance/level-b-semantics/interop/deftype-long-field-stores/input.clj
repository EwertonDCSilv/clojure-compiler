;; set! of ^long mutable deftype fields (#1385): values that are Longs by
;; construction skip the field coercion; any other value keeps it.
(defprotocol Counter
  (state [c])
  (step [c])
  (back [c])
  (mix [c])
  (put [c x])
  (put-literal [c]))

(deftype Cursor [^:unsynchronized-mutable ^long pos
                 ^:unsynchronized-mutable ^long other]
  Counter
  (state [_] [pos other])
  (step [_] (set! pos (inc pos)) pos)
  (back [_] (set! pos (dec pos)) pos)
  (mix [_] (set! other (* 2 (inc other))) (set! pos (- pos other)) (set! pos (+ pos 1 other)) pos)
  (put [_ x] (set! pos (long x)) pos)
  (put-literal [_] (set! pos 7) (set! other pos) [pos other]))

(defn outcome [f]
  (try (f) (catch Exception _ :thrown)))

(def c (Cursor. 0 5))
(prn (step c) (step c) (back c) (mix c) (state c) (put-literal c))

(def fix-max 4611686018427387903)
(def edge (Cursor. fix-max 0))
(prn (step edge) (class (step edge)) (back edge) (back edge) (state edge))

(def top (Cursor. 9223372036854775806 0))
(prn (step top) (outcome #(step top)) (state top))

(def p (Cursor. 0 0))
(prn (put p 2.7) (put p -2.7) (put p 3N) (put p (bit-shift-left 1 62)) (put p 12))
(prn (outcome #(put p 1e30)) (outcome #(put p "s")) (outcome #(put p nil)) (state p))
