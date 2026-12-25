<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ListedNamesWorkflow
{
    private const STEPS = ['first' => 'wait', 'second' => 'skip', 'third' => 'wait'];

    #[WorkflowMethod('ListedNames')]
    public function run()
    {
        $result = [];
        foreach (['large', 'small'] as $method) {
            $result[] = $this->$method(1);
        }
        foreach (self::STEPS as $key => $step) {
            $result[$key] = yield from $this->$step();
        }

        foreach (self::STEPS as $step) {
            $result[] = yield $this->$step();
        }

        return $result;
    }

    private function large(int $value): int
    {
        return $value + 10;
    }

    private function small(int $value): int
    {
        return $value - 10;
    }

    private function wait(): \Generator
    {
        yield Workflow::timer(1);

        return 'waited';
    }

    private function skip(): \Generator
    {
        yield;

        return 'skipped';
    }
}
