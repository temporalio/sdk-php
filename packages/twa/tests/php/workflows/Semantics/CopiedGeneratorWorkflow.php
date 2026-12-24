<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CopiedGeneratorWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $copy = $shipping = $this->ship();
        yield $shipping;
        yield $copy;
    }

    private function ship()
    {
        yield Shop::activities()->ship();
    }
}
