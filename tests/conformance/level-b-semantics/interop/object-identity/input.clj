(ns object-identity)

(def read-eof (Object.))
(def read-finished (java.lang.Object.))

(let [no-match (new Object)
      entries {read-eof :eof read-finished :finished no-match :miss}]
  (prn (identical? read-eof read-eof)
       (identical? read-eof read-finished)
       (= read-eof no-match))
  (prn (get entries read-eof) (get entries read-finished)
       (get entries no-match) (get entries (Object.) :absent))
  (prn (instance? Object no-match)
       (= (.getClass no-match) (.getClass read-finished)))
  (prn (.startsWith (str read-eof) "java.lang.Object")
       (.startsWith (pr-str read-eof) "#object[java.lang.Object ")))
