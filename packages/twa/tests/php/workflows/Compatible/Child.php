<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class Child
{
    #[Workflow\WorkflowMethod('Child')]
    public function run(string $id): string
    {
        return $id;
    }

    #[Workflow\SignalMethod]
    public function go(): void
    {
    }
}
