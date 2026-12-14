import { useEffect, useRef, useState } from 'react'

interface SplashScreenProps {
  dark: boolean
  onDone: () => void
}

const TITLE = 'Naxios'

export function SplashScreen({ dark, onDone }: SplashScreenProps) {
  const videoRef = useRef<HTMLVideoElement>(null)
  const [loopsDone, setLoopsDone] = useState(0)
  const [typedLen, setTypedLen] = useState(0)
  const [fading, setFading] = useState(false)

  useEffect(() => {
    const timers: number[] = []
    for (let i = 1; i <= TITLE.length; i++) {
      timers.push(
        window.setTimeout(() => {
          setTypedLen(i)
        }, 320 + i * 240),
      )
    }
    return () => timers.forEach(clearTimeout)
  }, [])

  const finish = () => {
    setFading(true)
    window.setTimeout(onDone, 250)
  }

  useEffect(() => {
    // H12: Never permanently lock users out if MP4 playback fails or is blocked by WebView2.
    const fallback = window.setTimeout(finish, 4500)
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' || e.key === 'Enter' || e.key === ' ') {
        finish()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => {
      window.clearTimeout(fallback)
      window.removeEventListener('keydown', onKey)
    }
  }, [])

  const handleEnded = () => {
    const next = loopsDone + 1
    setLoopsDone(next)
    if (next < 2) {
      const v = videoRef.current
      if (v) {
        v.currentTime = 0
        void v.play().catch(finish)
      }
    } else {
      finish()
    }
  }

  return (
    <div
      onClick={finish}
      className={`fixed inset-0 z-50 flex cursor-pointer items-end justify-center overflow-hidden transition-opacity duration-350 ${
        fading ? 'opacity-0 pointer-events-none' : 'opacity-100'
      }`}
    >
      <video
        ref={videoRef}
        src={dark ? '/Naxios-ouverture-sombre.mp4' : '/Naxios-ouverture-clair.mp4'}
        autoPlay
        muted
        playsInline
        onEnded={handleEnded}
        onError={finish}
        className="absolute inset-0 h-full w-full object-cover"
      />

      <div className="relative z-10 mb-16 flex flex-col items-center gap-3">
        <div className="flex items-center gap-1">
          <span
            className={`text-5xl font-bold tracking-tight ${
              dark ? 'text-white' : 'text-[#181930]'
            }`}
          >
            {TITLE.slice(0, typedLen)}
          </span>
          <span
            className={`animate-caret inline-block h-10 w-[3px] rounded-full ${
              dark ? 'bg-sky-300' : 'bg-indigo-600'
            }`}
          />
        </div>
        <p
          className={`text-xs font-medium tracking-widest uppercase transition-opacity duration-500 ${
            typedLen >= TITLE.length ? 'opacity-75' : 'opacity-0'
          } ${dark ? 'text-slate-300' : 'text-slate-700'}`}
        >
          Local-First Engineering Workspace
        </p>
      </div>
    </div>
  )
}
