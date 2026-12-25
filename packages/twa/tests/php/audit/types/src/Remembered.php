<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Remembered
{
    #[WorkflowMethod]
    public function run()
    {
        $checker = Workflow::newActivityStub(Checker::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        if ($this->last(yield $checker->rows()) !== null) {
            yield $checker->paid();
        }

        return 1;
    }

    private function last(array $rows)
    {
        $last = null;
        foreach ($rows as $row) {
            $last = $row;
        }

        return $last;
    }
}
