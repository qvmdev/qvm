import { useEffect, useRef } from 'react'

/**
 * Marks each `data-reveal` element inside the returned ref the first time it scrolls into view.
 * The stylesheet decides what that looks like, and hides nothing for people who prefer less motion.
 */
export function useReveal<T extends HTMLElement>() {
  const ref = useRef<T>(null)
  useEffect(() => {
    const watch = new IntersectionObserver((entries) => {
      for (const { isIntersecting, target } of entries) {
        if (!isIntersecting) continue
        target.setAttribute('data-seen', '')
        watch.unobserve(target)
      }
    }, { rootMargin: '0px 0px -12% 0px' })
    ref.current?.querySelectorAll('[data-reveal]').forEach((el) => watch.observe(el))
    return () => watch.disconnect()
  }, [])
  return ref
}
