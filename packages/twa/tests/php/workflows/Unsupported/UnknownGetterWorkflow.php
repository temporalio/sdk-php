<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class HiddenCount
{
    private int $number;

    public function __construct(int $number)
    {
        $this->number = $number;
    }

    public function number(): int
    {
        return $this->number;
    }
}

#[WorkflowInterface]
final class UnknownGetterWorkflow
{
    #[WorkflowMethod]
    public function run($value): string
    {
        $count = new HiddenCount($value);

        return $count->number() === 2 ? 'two' : 'other';
    }
}
