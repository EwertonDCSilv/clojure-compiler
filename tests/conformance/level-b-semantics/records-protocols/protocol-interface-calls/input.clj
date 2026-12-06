(ns c.protocols)

(defprotocol OnEnter
  (enter [this context]))

(defprotocol OnError
  (error [this context exception]))

(defprotocol Named
  (label [this]))

(defrecord Stage [name]
  OnEnter
  (enter [_ context] (update context :seen conj name))
  OnError
  (error [_ context exception] (assoc context :error (ex-message exception)))
  Named
  (label [_] (str "stage " name)))

(defn run-enter [component context]
  (.enter ^c.protocols.OnEnter component context))

(defn run-error [component context exception]
  (.error ^c.protocols.OnError component context exception))

(defn -main []
  (let [a (->Stage :a)
        b (->Stage :b)]
    (println (run-enter b (run-enter a {:seen []})))
    (println (run-error a {} (ex-info "boom" {})))
    (println (.label ^c.protocols.Named a))
    (println (map #(.label ^c.protocols.Named %) [a b]))))

(-main)
