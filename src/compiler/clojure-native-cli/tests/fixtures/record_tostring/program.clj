(ns record-tostring-probe)

(def calls (atom []))

(defrecord Node [text]
  Object
  (toString [_]
    (swap! calls conj text)
    (str "<" text ">")))

(defrecord Nullable []
  java.lang.Object
  (toString [_] nil))

(defrecord Failing []
  Object
  (toString [_] (throw (ex-info "node failed" {}))))

(let [first-node (->Node "one")
      second-node (->Node "two")
      nullable (->Nullable)]
  (prn (str first-node) (.toString second-node))
  (prn (str "[" first-node ":" second-node "]") @calls)
  (prn (str nullable) (.toString nullable) (str "[" nullable "]"))
  (prn (string? (pr-str first-node)) @calls)
  (prn (try (str (->Failing))
         (catch Exception e (ex-message e))
         (finally (swap! calls conj :clean)))
       (last @calls)))
