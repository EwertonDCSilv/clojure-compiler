(ns hint.types)
(deftype Frame [payload length])
(deftype Other [payload])

(ns hint.use (:import [hint.types Frame Other]))
(defn project
  "Reads the field of a hinted argument."
  ([^Frame x] (.payload x))
  ([^Other x ^Frame fallback]
   [(.payload x) (.-payload fallback)]))
(defn capture [^Frame x]
  (fn [] (.payload x)))
(defn shadow [^Frame x]
  (let [saved (capture x)
        ^Other x (hint.types.Other. :inner)]
    [(.payload x) (saved)]))
(defn shadow-without-type [^Frame x]
  ((fn [x] (.length x)) "plain"))
(defn explicit-hint [^Frame x]
  (.-payload ^Other x))
(defn loop-hint [^Frame x]
  (loop [first (.-payload x)
         ^Other x (hint.types.Other. :loop)]
    [first (.-payload x)]))

(prn (project (hint.types.Frame. :frame 99)))
(prn (project (hint.types.Other. :other) (hint.types.Frame. :fallback 99)))
(prn (shadow (hint.types.Frame. :outer 99)))
(prn (shadow-without-type (hint.types.Frame. :outer 99)))
(prn (loop-hint (hint.types.Frame. :initial 99)))
(prn (explicit-hint (hint.types.Other. :override)))
