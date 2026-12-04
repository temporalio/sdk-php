<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Events;

use Temporal\Worker\FeatureFlags;

/**
 * @mixin EventEmitterInterface
 * @mixin EventListenerInterface
 *
 * @template T of string
 */
trait EventEmitterTrait
{
    /**
     * @var array<T, \SplQueue<callable>>
     */
    protected array $once = [];

    private bool $emittingLayers = false;
    private bool $layersRerunRequested = false;

    public function once(string $event, callable $then): static
    {
        ($this->once[$event] ??= new \SplQueue())->enqueue($then);

        return $this;
    }

    public function emit(string $event, array $arguments = []): void
    {
        // Re-read: a nested emit of the same event drops the queue, a later once() makes a new one.
        while (true) {
            $queue = $this->once[$event] ?? null;

            if ($queue === null || $queue->isEmpty()) {
                unset($this->once[$event]);
                return;
            }

            $callback = $queue->dequeue();
            $callback(...$arguments);
        }
    }

    protected function emitLayers(string ...$layers): void
    {
        if (!FeatureFlags::$flatWorkflowLoop) {
            foreach ($layers as $layer) {
                $this->emit($layer);
            }
            return;
        }

        if ($this->emittingLayers) {
            $this->layersRerunRequested = true;
            return;
        }

        $this->emittingLayers = true;
        try {
            while ($this->emitLayersUntilRerunRequested($layers)) {
                $this->layersRerunRequested = false;
            }
        } finally {
            $this->emittingLayers = false;
            $this->layersRerunRequested = false;
        }
    }

    /**
     * @param array<string> $layers
     */
    private function emitLayersUntilRerunRequested(array $layers): bool
    {
        foreach ($layers as $layer) {
            while (true) {
                $queue = $this->once[$layer] ?? null;

                if ($queue === null || $queue->isEmpty()) {
                    unset($this->once[$layer]);
                    break;
                }

                $callback = $queue->dequeue();
                $callback();

                if ($this->layersRerunRequested) {
                    return true;
                }
            }
        }

        return false;
    }
}
