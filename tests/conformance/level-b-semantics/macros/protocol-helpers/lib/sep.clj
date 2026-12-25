(ns lib.sep
  (:require [clojure.string :as string]))

;; A helper namespace with a protocol, as camel-snake-kebab's
;; string-separator: macros of another namespace call it while they expand
;; (#1224). The compiled program has no reify of a protocol yet (#540), so
;; the reify lives in a macro body of lib.conv, which only the build-time
;; interpreter evaluates.

(defprotocol Separator
  (split [this s] "Splits s at this separator."))

(extend-protocol Separator
  String
  (split [this s] (string/split s (re-pattern this)))
  java.util.regex.Pattern
  (split [this s] (string/split s this)))

(extend-type clojure.lang.Keyword
  Separator
  (split [this s] (split (name this) s)))

(defn classify [c]
  (cond (re-matches #"[A-Z]" (str c)) :upper
        (contains? #{\- \_ \space} c) :space
        :else :lower))

(defn generic-split [s]
  (loop [result (transient []) start 0 current 0]
    (let [add (fn [end] (if (> end start) (conj! result (.substring s start end)) result))]
      (cond (>= current (.length s)) (persistent! (add current))
            (= :space (classify (nth s current))) (recur (add current) (inc current) (inc current))
            (and (pos? current) (= :upper (classify (nth s current))))
            (recur (add current) current (inc current))
            :else (recur result start (inc current))))))

(defn convert-case [first-fn rest-fn sep s & {:keys [separator] :or {separator generic-split}}]
  (let [[head & more] (if (fn? separator) (separator s) (split separator s))]
    (string/join sep (cons (first-fn head) (map rest-fn more)))))

(defn shout [s] (string/upper-case s))
