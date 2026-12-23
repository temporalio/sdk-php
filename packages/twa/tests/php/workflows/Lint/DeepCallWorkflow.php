<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DeepCallWorkflow
{
    public function __construct(private readonly Pricing $pricing = new Pricing())
    {
    }

    #[WorkflowMethod]
    public function run(int $amount)
    {
        return $this->pricing->total($amount);
    }
}
