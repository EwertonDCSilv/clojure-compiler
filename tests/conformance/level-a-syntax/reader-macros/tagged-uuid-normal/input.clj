(ns reader-macros.tagged-uuid)

(def id #uuid "550e8400-e29b-41d4-a716-446655440000")

(prn id)
(println id)
(println (str id))
(println (uuid? id) (uuid? (str id)) (uuid? nil))
(println (= id #uuid "550E8400-E29B-41D4-A716-446655440000"))
(println (= id #uuid "550e8400-e29b-41d4-a716-446655440001"))
(println (get {id :found} #uuid "550e8400-e29b-41d4-a716-446655440000"))
(println (contains? #{id} #uuid "550e8400-e29b-41d4-a716-446655440000"))
(prn [id {:id id}])
(println (pr-str id) (str [id]))
