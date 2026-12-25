<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AnonymousClassWorkflow
{
    #[WorkflowMethod('AnonymousClass')]
    public function run(string $name)
    {
        yield Workflow::timer(1);
        $limit = 3;
        $counters = [new class(1) { public function __construct(public int $value) {} }, new class(2) { public function __construct(public int $value) {} }];
        $counter = new class($name, step: $limit) implements \Countable {
            private static int $limit = 7;
            private int $count = 0;

            public function __construct(public readonly string $text, private readonly int $step)
            {
                
            }

            public function advance(): static
            {
                $this->count += $this->step;

                return $this;
            }

            public function count(): int
            {
                return $this->count;
            }
        };
        $counter->advance()->advance();

        return [$counter->text, $counter->count(), $counter instanceof \Countable, $counters[0]->value + $counters[1]->value, $limit];
    }
}
