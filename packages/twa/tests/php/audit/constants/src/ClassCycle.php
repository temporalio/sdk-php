<?php

declare(strict_types=1);

namespace Example\Constants;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClassCycle
{
    private const A = self::B;
    private const B = self::A;

    #[WorkflowMethod]
    public function run(int $value = self::A)
    {
        return $value;
    }
}
