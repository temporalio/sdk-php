<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StoredGeneratorWorkflow
{
    private $shipping;

    #[WorkflowMethod]
    public function run()
    {
        $this->shipping = $this->ship();
        yield $this->shipping;
        yield $this->shipping;
    }

    private function ship()
    {
        yield Shop::activities()->ship();
    }
}
