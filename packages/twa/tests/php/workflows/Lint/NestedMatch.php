<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedMatch
{
    private const KEY = 1;

    #[WorkflowMethod]
    public function run()
    {
        return match (self::KEY) {
                    1 => match (self::KEY + 1) {
                        3 => time(),
                        default => 0,
                    },
                    default => 1,
                };
    }
}
