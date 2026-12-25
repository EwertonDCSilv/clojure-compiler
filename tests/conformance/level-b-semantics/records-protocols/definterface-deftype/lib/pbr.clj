(ns lib.pbr)

;; An interface whose methods share names with clojure.core functions: on the
;; JVM, definterface defines no Var, so `update` and `range` keep their meaning.
(definterface IStore
  (^long size [])
  (update [k f])
  (range [^long lo ^long hi]))

(deftype Store [m]
  IStore
  (size [_] (count m))
  (update [_ k f] (Store. (clojure.core/update m k f)))
  (range [_ lo hi] (filter #(<= lo % hi) (keys m))))

(defn grow [^IStore s k] (.update s k (fnil inc 0)))
