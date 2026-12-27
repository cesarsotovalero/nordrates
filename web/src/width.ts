import { type RefObject, useEffect, useRef, useState } from 'react'

/** The width of an element, for drawings that fill it. */
export function useWidth<T extends HTMLElement>(): [RefObject<T | null>, number] {
  const [width, setWidth] = useState(640)
  const box = useRef<T>(null)
  useEffect(() => {
    if (!box.current) return
    const observer = new ResizeObserver(([entry]) => entry && setWidth(entry.contentRect.width))
    observer.observe(box.current)
    return () => observer.disconnect()
  }, [])
  return [box, width]
}
