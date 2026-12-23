<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReturnedEffect
{
    #[WorkflowMethod]
    public function run()
    {
        return yield \Temporal\Workflow::sideEffect($this->make());
    }

    private function make(): \Closure
    {
        return static fn () => time();
    }
}
