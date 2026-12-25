;; java.net.URI and uri?, as clojure.spec.gen.alpha builds URIs with
;; URI/create (#1309). Two URIs of the same text are equal on the JVM but
;; only identical ones natively, so only identity is compared here.
(def u (java.net.URI/create "http://example.com/a?b=1"))
(def v (java.net.URI. "urn:isbn:0451450523"))
(prn (uri? u) (uri? v) (uri? "http://example.com") (uri? nil))
(prn (str u) (.toString v) (instance? java.net.URI u) (class v) (= u u))
(prn (map str [u v]))
