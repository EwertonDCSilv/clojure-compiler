(ns uuid-from-string
  (:import (java.util UUID)))

(def u (UUID/fromString "550e8400-e29b-41d4-a716-446655440000"))
(prn u (class u) (= java.util.UUID (class u)) (instance? UUID u))
(prn (= u #uuid "550e8400-e29b-41d4-a716-446655440000") (uuid? u))
(def upper (java.util.UUID/fromString "550E8400-E29B-41D4-A716-446655440000"))
(prn upper (str upper) (= u upper) (contains? #{u} upper))
(defmulti kind class)
(defmethod kind UUID [_] :uuid)
(defmethod kind :default [_] :other)
(prn (kind u) (kind "x"))
(prn (str (UUID/fromString "1-2-3-4-5")) (str (UUID/fromString "+a-b-c-d-123456789abcdef")))
(doseq [s ["nope" "550e8400-e29b-41d4-a716-446655440000-1" "1-2-3-4-5-6"
           "1-2-3-4-" "550e8400-e29b-41d4-a716-44665544000z"]]
  (try
    (UUID/fromString s)
    (catch IllegalArgumentException e
      (prn (class e) (.getMessage e)))))
(prn (= UUID (class (UUID/randomUUID))))
