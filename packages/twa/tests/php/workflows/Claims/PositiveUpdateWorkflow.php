<?php

declare(strict_types=1);

namespace App\Claims;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PositiveUpdateWorkflow
{
    private int $number = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->number > 0);
    }

    #[UpdateMethod]
    public function set(int $number): void
    {
        $this->number = $number;
    }

    #[UpdateValidatorMethod(forUpdate: 'set')]
    public function validate(int $number): void
    {
        if ($number < 0) {
            throw new \InvalidArgumentException('negative');
        }
    }
}
