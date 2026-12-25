<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DefaultRandomizer
{
    #[WorkflowMethod]
    public function run()
    {
        (new \Random\Randomizer())->getInt(1, 5);
        $r = new \Random\Randomizer();
        $r->getBytes(2);
        (new \Random\Randomizer(new \Random\Engine\Mt19937(1)))->getInt(1, 5);
    }
}
