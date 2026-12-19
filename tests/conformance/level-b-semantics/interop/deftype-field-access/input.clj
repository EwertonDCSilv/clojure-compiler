(ns fieldscope)

(def attempts (atom 0))
(deftype Frame [source-log-frames extra])

(defn create-frame []
  (swap! attempts inc)
  (Frame. {:line 7} nil))

(prn (.source-log-frames ^Frame (create-frame)) @attempts)
(prn (.-source-log-frames ^fieldscope.Frame (Frame. :full nil)))
(prn (try (.-source-log-frames ^Frame (identity :wrong)) (catch Exception _ :bad)))

(ns fieldconsumer (:import [fieldscope Frame]))

(prn (.source-log-frames ^Frame (fieldscope.Frame. :imported nil)))
