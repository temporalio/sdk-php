<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class ConstructedCount
{
    public int $number;

    public function __construct(int $number)
    {
        $this->number = $number;
    }
}

#[WorkflowInterface]
final class UnknownConstructorArgumentWorkflow
{
    #[WorkflowMethod]
    public function run($value): string
    {
        $count = new ConstructedCount($value);

        return $count->number === 2 ? 'two' : 'other';
    }
}
