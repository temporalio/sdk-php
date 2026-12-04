<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use Temporal\Worker\Transport\CommandBatch;
use Temporal\Worker\Transport\HostConnectionInterface;

final class RecordedRoadRunner implements HostConnectionInterface
{
    /** @var list<string> */
    public array $outputs = [];

    private int $next = 0;

    /**
     * @param list<array{string, string}> $batches
     */
    public function __construct(
        private readonly array $batches,
    ) {}

    public function waitBatch(): ?CommandBatch
    {
        $batch = $this->batches[$this->next++] ?? null;
        if ($batch === null) {
            return null;
        }

        return new CommandBatch($batch[0], \json_decode($batch[1], true));
    }

    public function send(string $frame): void
    {
        $this->outputs[] = $frame;
    }

    public function error(\Throwable $error): void
    {
        throw $error;
    }
}
