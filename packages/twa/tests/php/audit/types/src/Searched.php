<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Searched
{
    #[WorkflowMethod]
    public function run()
    {
        $checker = Workflow::newActivityStub(Checker::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $found = $this->first(yield $checker->names());
        if ($found !== null) {
            yield $checker->paid();
        }

        return 1;
    }

    private function first(array $names): ?string
    {
        foreach ($names as $name) {
            return $name;
        }

        return null;
    }
}
