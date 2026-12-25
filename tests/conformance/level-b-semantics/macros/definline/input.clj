(ns app.main)

(definline twice [x]
  `(* 2 ~x))

(definline element-nss*
  "The namespaces of `element`, as clojure.data.xml.event's."
  [element]
  `(get (meta ~element) :nss {}))

(definline shout [^String s]
  `(.toUpperCase ~s))

(definline pair [a b]
  `[~a {:b ~b} #{~a}])

(println (twice 21) (map twice [1 2]) (macroexpand '(twice 3)))
(println (element-nss* (with-meta [] {:nss {:x "u"}})) (element-nss* {}))
(println (shout "a b/c") (pair 1 2))
(println (fn? twice) (var? #'twice) (twice (twice 1.5)))
