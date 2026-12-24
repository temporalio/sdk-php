<?php

declare(strict_types=1);

namespace App\Products;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInit;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InitScalarWorkflow
{
    #[WorkflowInit]
    public function __construct(private readonly int $limit, private readonly string $name) {}

    #[WorkflowMethod('InitScalar')]
    public function run()
    {
        for ($round = 0; $round < $this->limit; ++$round) {
            yield Workflow::timer(1);
        }

        return $this->name;
    }
}
