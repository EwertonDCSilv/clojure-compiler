(ns macros.class-members-and-user-names)

;; A user function named like a host static member is not what Class/member
;; calls, also when a defmacro makes the build-time interpreter evaluate the
;; definitions, as no.en.core's pow does (#870).

(defn pow [n x] (Math/pow n x))
(defn abs [x] (if (neg? x) [:user-abs x] (Math/abs x)))
(def byte-scale {"B" (pow 1024 0) "KB" (pow 1024 1)})
(defmacro prog1 [x & body] `(let [result# ~x] ~@body result#))
(println (pow 2 3) (abs -5) (abs 5) byte-scale (prog1 :first :second))
