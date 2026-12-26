param([Parameter(Mandatory)][long]$WindowHandle)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$root = [Windows.Automation.AutomationElement]::FromHandle([IntPtr]$WindowHandle)
$condition = [Windows.Automation.Condition]::TrueCondition

function Read-Element($element) {
    $current = $element.Current
    $value = $null
    $protected = $null
    $readonly = $null
    $help = $null
    $valuePattern = $null
    $expanded = $null
    $expansion = $null
    if ($element.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$expansion)) {
        $expanded = $expansion.Current.ExpandCollapseState.ToString()
    }
    if ($current.ControlType -eq [Windows.Automation.ControlType]::Edit -or
        $current.ControlType -eq [Windows.Automation.ControlType]::ComboBox) {
        if ($current.IsPassword) {
            # Keep actual password values out of both JSON and diagnostics.
            $valuePattern = $null
            $textPattern = $null
            $hasValue = $element.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$valuePattern)
            $hasText = $element.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$textPattern)
            $protected = @{
                value_pattern = $hasValue
                value_empty = !$hasValue -or [string]::IsNullOrEmpty($valuePattern.Current.Value)
                text_pattern = $hasText
                text_empty = !$hasText -or [string]::IsNullOrEmpty($textPattern.DocumentRange.GetText(-1))
            }
        } elseif ($element.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$valuePattern)) {
            $valueState = $valuePattern.Current
            $value = $valueState.Value
            $readonly = $valueState.IsReadOnly
            $help = $current.HelpText
        }
    }
    $range = $null
    $rangePattern = $null
    # Any element that offers RangeValue: Slider, Spinner (NumberBox), progress,
    # scroll bars. The pattern answers whether or not the control type is one
    # the probe used to special-case.
    if ($element.TryGetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern, [ref]$rangePattern)) {
        $state = $rangePattern.Current
        $range = @{ minimum = $state.Minimum; maximum = $state.Maximum; value = $state.Value; small_change = $state.SmallChange; large_change = $state.LargeChange; readonly = $state.IsReadOnly }
    }
    $toggle = $null
    $selectionItem = $null
    $toggleState = if ($element.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$toggle)) {
        $toggle.Current.ToggleState.ToString()
    }
    $selected = if ($element.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$selectionItem)) {
        $selectionItem.Current.IsSelected
    }
    $rect = $current.BoundingRectangle
    return @{
        enabled = $current.IsEnabled
        toggle = $toggleState
        expanded = $expanded
        selected = $selected
        bounds = @($rect.X, $rect.Y, $rect.Width, $rect.Height)
        value = $value
        range = $range
        readonly = $readonly
        help = $help
        name = $current.Name
        role = $current.ControlType.ProgrammaticName
        focused = $current.HasKeyboardFocus
        focusable = $current.IsKeyboardFocusable
        password = $current.IsPassword
        protected = $protected
        dialog = $element.GetCurrentPropertyValue([Windows.Automation.AutomationElementIdentifiers]::IsDialogProperty, $true)
    }
}

while ($request = [Console]::ReadLine()) {
    try {
        switch ($request) {
            'tree' {
                $result = @($root.FindAll('Descendants', $condition) | ForEach-Object { Read-Element $_ })
            }
            { $_ -match '^(focus|invoke|expand|collapse|toggle) ' } {
                $operation, $rest = $request.Split(' ', 2)
                # A tab separates an optional control type filter from the name,
                # because names such as "Alpha Enabled" contain spaces.
                $name, $role = $rest.Split([char]9, 2)
                $match = [Windows.Automation.PropertyCondition]::new(
                    [Windows.Automation.AutomationElement]::NameProperty, $name)
                # Optional control type filter, e.g. "focus Value ControlType.Edit",
                # disambiguates a text box from a slider with the same name.
                if ($role) {
                    $typeName = $role -replace '^ControlType\.', ''
                    $typeCondition = [Windows.Automation.PropertyCondition]::new(
                        [Windows.Automation.AutomationElement]::ControlTypeProperty,
                        [Windows.Automation.ControlType]::$typeName)
                    $match = [Windows.Automation.AndCondition]::new($match, $typeCondition)
                }
                # A popup may precede its owner in the UIA tree. A menu row
                # named like the trigger (e.g. Green) is not the collapse target.
                if ($operation -eq 'collapse') {
                    $expandable = [Windows.Automation.PropertyCondition]::new(
                        [Windows.Automation.AutomationElement]::IsExpandCollapsePatternAvailableProperty, $true)
                    $match = [Windows.Automation.AndCondition]::new($match, $expandable)
                }
                $element = $root.FindFirst('Descendants', $match)
                if ($null -eq $element) { throw "No accessible element named '$name'" }
                switch ($operation) {
                    'focus' { $element.SetFocus() }
                    'invoke' { $element.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
                    'expand' { $element.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand() }
                    'collapse' { $element.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Collapse() }
                    'toggle' { $element.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle() }
                }
                $result = $true
            }
            default { throw "Unknown command: $request" }
        }
        ConvertTo-Json -InputObject @{ result = $result } -Compress -Depth 4
    } catch {
        $message = $_.Exception.Message
        # The localized COM message may be empty or just "Unrecognized error."
        if ($_.Exception.GetBaseException() -is [Windows.Automation.ElementNotEnabledException]) {
            $message = "UIA element not enabled: $message"
        }
        ConvertTo-Json -InputObject @{ error = $message } -Compress
    }
}
