<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LooseSwitchWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $count = 5;
        switch (true) {
            case $count:
                yield Shop::activities()->ship();
        }
    }
}
