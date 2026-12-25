(ns app.main
  (:require [lib.pbr :as pbr])
  (:import [lib.pbr Store]))

(definterface Reader
  (readChar [])
  (unreadChar [c]))

(deftype StringReader [s ^:unsynchronized-mutable pos]
  Reader
  (readChar [_]
    (if (< pos (count s))
      (let [c (nth s pos)] (set! pos (inc pos)) c)
      :eof))
  (unreadChar [_ c] (set! pos (dec pos)) c))

(defn read-two [^Reader r] [(.readChar r) (.readChar r)])

(let [r (StringReader. "ab" 0)]
  (println (read-two r) (.readChar r) (.unreadChar r \b) (.readChar r)))

(let [s (-> (Store. {1 :a}) (pbr/grow 2) (pbr/grow 2) (.update 5 (constantly 0)))]
  (println (.size s) (sort (.range s 2 9)) (.size (pbr/grow (Store. {}) 7))))

(println (update {:a 1} :a inc) (range 3) (instance? lib.pbr.IStore (Store. {})))
