<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CoroutineCallablesWorkflow
{
    private $stored;

    #[WorkflowMethod]
    public function run()
    {
        $this->stored = [$this, 'later'];

        return [
            yield Workflow::async([self::class, 'still']),
            yield Workflow::async(self::still(...)),
            yield Workflow::async($this->stored),
            yield $this->started([self::class, 'still']),
        ];
    }

    private function started(callable $step): object
    {
        return Workflow::async($step);
    }

    public function later(): \Generator
    {
        yield Workflow::timer(2);

        return 'later';
    }

    public static function still(): \Generator
    {
        yield Workflow::timer(1);

        return 'still';
    }
}
