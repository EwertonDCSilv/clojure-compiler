(ns records-protocols.deftype-protocols)

(defprotocol SessionStore
  (read-session [store key])
  (write-session [store key data])
  (delete-session [store key]))

;; The shape of ring.middleware.session.memory/MemoryStore.
(deftype MemoryStore [session-map]
  SessionStore
  (read-session [_ key]
    (@session-map key))
  (write-session [_ key data]
    (let [key (or key "generated")]
      (swap! session-map assoc key data)
      key))
  (delete-session [_ key]
    (swap! session-map dissoc key)
    nil))

(ns-unmap *ns* '->MemoryStore)

(defn memory-store
  ([] (memory-store (atom {})))
  ([session-atom] (MemoryStore. session-atom)))

(def store (memory-store))
(prn (write-session store "a" {:user 1}))
(prn (write-session store nil {:user 2}))
(prn (read-session store "a") (read-session store "generated") (read-session store "missing"))
(prn (delete-session store "a") (read-session store "a"))
(prn (satisfies? SessionStore store) (satisfies? SessionStore {}))
