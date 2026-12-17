(def registrations (atom 0))
(defmulti render (fn [kind value] kind))
(defmethod render :default [_ value] [:default value])
(defn attach [kind label]
  (defmethod render (do (swap! registrations inc) kind)
    [_ value] [label value]))
(prn (render :a 0))
(let [registered (attach :a [:first])]
  (prn (registered :a 1))
  (attach :b [:second])
  (attach :a [:replacement])
  (prn @registrations (registered :a 2) (render :b 3) (render :else 4)))
