<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use Spiral\Attributes\AttributeReader;
use Temporal\Internal\Declaration\Reader\WorkflowReader;

final class Scenario
{
    /**
     * @param class-string $workflow
     * @param list<list<Inbound>> $rounds
     */
    public function __construct(
        public readonly string $workflow,
        public readonly array $input = [],
        public readonly array $rounds = [],
        public readonly Outcome $outcome = Outcome::Completed,
        public readonly bool $replay = false,
        public readonly ?string $failingActivity = null,
    ) {}

    public function workflowType(): string
    {
        return (new WorkflowReader(new AttributeReader()))->fromClass($this->workflow)->getID();
    }
}
